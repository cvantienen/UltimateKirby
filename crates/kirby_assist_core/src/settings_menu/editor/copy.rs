//! Step clipboard and recipe/template copying for the sequence editor.
use super::*;

impl RecipeEditor {
    /// Copies the step.
    pub(super) fn copy_step(&mut self, key: (usize, usize), slot: usize) -> bool {
        let Some(r) = self.recipes.get(&key) else {
            return false;
        };
        let action = r.sequence.actions[slot];
        let delay = r.before[slot];
        if action == Action::Empty && delay == 0 {
            self.last_edit = Some("No action or delay to copy".into());
            return false;
        }
        self.step_clipboard = Some(vec![(action, delay)]);
        self.last_edit = Some("Step copied; paste before/after in any recipe".into());
        true
    }
    pub(super) fn paste_step(&mut self, key: (usize, usize), slot: usize, after: bool) -> bool {
        let Some(steps) = self.step_clipboard.as_deref() else {
            self.last_edit = Some("Copy a step first".into());
            return false;
        };
        let steps = steps.to_vec();
        self.insert_steps(key, slot + usize::from(after), &steps)
    }

    fn insert_steps(&mut self, key: (usize, usize), at: usize, steps: &[(Action, u8)]) -> bool {
        let Some(mut next) = self.recipes.get(&key).cloned() else { return false; };
        if at > usize::from(next.sequence.len) || steps.is_empty() { return false; }
        for (offset, &(action, delay)) in steps.iter().enumerate() {
            if next.sequence.reaction.active() && action.needs_ledge() {
                self.last_edit = Some("This step needs a ledge; choose a ledge recipe".into());
                return false;
            }
            let kind = next.kind_for(action);
            let i = at + offset;
            if !next.insert_step(i, (action, delay, kind), i < usize::from(next.sequence.len)) {
                self.limited = true;
                self.last_edit = Some(NO_ROOM.into());
                return false;
            }
        }
        self.commit_command(key, next, at, "Pasted steps with delays")
    }

    pub(in crate::settings_menu) fn range_marked(&self) -> bool { self.range_start.is_some() }

    pub(super) fn copy_range(&mut self, key: (usize, usize), slot: usize) {
        let Some(start) = self.range_start.take() else {
            self.range_start = Some(slot);
            self.last_edit = Some(format!("Range starts at step {}", slot + 1));
            return;
        };
        let Some(r) = self.recipes.get(&key) else { return; };
        if start.max(slot) >= usize::from(r.sequence.len) { return; }
        let steps: Vec<_> = (start.min(slot)..=start.max(slot))
            .map(|i| (r.sequence.actions[i], r.before[i])).collect();
        self.last_edit = Some(format!("Copied {} steps", steps.len()));
        self.step_clipboard = Some(steps);
    }
    /// Takes the copy request.
    pub fn take_copy_request(&mut self) -> bool {
        std::mem::take(&mut self.copy_requested)
    }
    /// Sets the copy sources.
    pub fn set_copy_sources(&mut self, sources: Vec<CopySource>) {
        self.copy_sources = sources;
        if let Some(Modal::Copy { group, item }) = self.modal.as_mut() {
            if *group != TEMPLATE_GROUP
                && !self.copy_sources.iter().any(|s| s.slot as usize == *group)
            {
                if let Some(first) = self.copy_sources.first() {
                    *group = first.slot as usize;
                    *item = 0;
                }
            }
        }
    }
    /// Sets the copy templates.
    pub fn set_copy_templates(&mut self, templates: &[crate::sequence_config::Template]) {
        self.copy_templates = templates.iter().map(|t| t.name.clone()).collect();
        if let Some(Modal::Copy { group, item }) = self.modal.as_mut() {
            if self.copy_sources.is_empty() && !self.copy_templates.is_empty() {
                *group = TEMPLATE_GROUP;
                *item = 0;
            }
        }
    }
    /// Copies the sources in.
    pub(super) fn copy_sources_in(&self, group: usize) -> impl Iterator<Item = &CopySource> {
        self.copy_sources
            .iter()
            .filter(move |s| s.slot as usize == group)
    }
    /// Copies the count.
    pub(super) fn copy_count(&self, group: usize) -> usize {
        if group == TEMPLATE_GROUP {
            self.copy_templates.len()
        } else {
            self.copy_sources_in(group).count()
        }
    }
    /// Takes the template apply.
    pub fn take_template_apply(&mut self) -> Option<usize> {
        self.template_apply.take()
    }
    /// Applies the generic template.
    pub fn apply_generic_template(
        &mut self,
        destination: (usize, usize),
        sequence: Sequence,
    ) -> bool {
        // This key cannot alias a fighter recipe or its unsaved draft.
        self.apply_template(destination, (usize::MAX, 0), sequence)
    }
    /// Takes the copy apply.
    pub fn take_copy_apply(
        &mut self,
    ) -> Option<(
        crate::fighters::fighter_profiles::presets::PresetSlot,
        usize,
    )> {
        self.copy_apply.take()
    }
    /// Rejects the copy.
    pub fn reject_copy(&mut self) {
        self.last_edit = Some("Source recipe is no longer available; nothing changed".into());
    }
    /// Applies the template.
    pub fn apply_template(
        &mut self,
        destination: (usize, usize),
        source: (usize, usize),
        fallback: Sequence,
    ) -> bool {
        if destination == source {
            return false;
        }
        let Some(target) = self.recipes.get(&destination) else {
            return false;
        };
        let activation = target.sequence.while_held;
        let reaction = target.sequence.reaction;
        let mut next = self
            .recipes
            .get(&source)
            .cloned()
            .unwrap_or_else(|| Recipe::new(fallback));
        if self.insert_source {
            let Some(slot) = self.selected_slot(destination) else { return false; };
            let mut steps = Vec::new();
            let mut delay = next.sequence.start_delay;
            while delay > 0 {
                let frames = delay.min(u16::from(u8::MAX)) as u8;
                steps.push((Action::Wait(frames), 0));
                delay -= u16::from(frames);
            }
            steps.extend(next.sequence.actions().iter().enumerate()
                .filter(|(i, action)| **action != Action::Empty || next.before[*i] != 0)
                .map(|(i, &action)| (action, next.before[i])));
            let changed = self.insert_steps(destination, slot + 1, &steps);
            if changed { self.dismiss(); self.clear_copy(); }
            return changed;
        }
        next.sequence.reaction = reaction;
        let Some(compiled) = next.compile().filter(|s| s.len != 0 && s.mode.is_none()) else {
            self.reject_copy();
            return false;
        };
        if let Err(error) = crate::policies::reaction_rules::validate_response(compiled) {
            self.last_edit = Some(format!("Cannot copy into this recipe: {error}"));
            return false;
        }
        next.button_recipe = destination.0 >= 5;
        next.sequence.while_held = next.button_recipe && activation;
        if next.sequence == target.sequence && next.before == target.before {
            self.last_edit = Some("Destination already has these actions and timings".into());
            self.dismiss();
            self.clear_copy();
            return false;
        }
        let changed = self.commit_command(
            destination,
            next,
            0,
            "Copied actions and timings; source and destination name unchanged",
        );
        if changed {
            self.dismiss();
            self.clear_copy();
        }
        changed
    }

}
