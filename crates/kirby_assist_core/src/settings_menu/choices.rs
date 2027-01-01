//! Stable choice indices: menu drafts never move another recipe's edits.
use super::*;
use crate::config::button_bindings::Builtin;
use crate::fighters::fighter_profiles::presets::SavedChoice;
use crate::sequence_config::{Action, Sequence};

pub struct Choice<'a> {
    /// Stable recipe identifier used on save.
    pub id: &'a str,
    /// Label displayed in the menu.
    pub name: &'a str,
    pub sequence: Sequence,
    pub allow_new: bool,
}
/// Identity of a menu choice. Resolving it never copies a timeline, so the
/// per-poll binding paths and list scans can ask about many choices cheaply.
pub(super) enum Source<'a> {
    Draft(&'a catalog::Draft),
    Saved(&'a SavedChoice),
    Builtin(Builtin),
    /// Universal editable B-reverse starter, available for every fighter.
    BReverse,
    Custom,
}
impl<'a> Source<'a> {
    pub fn id(&self) -> &'a str {
        match self {
            Self::Draft(d) => &d.id,
            Self::Saved(c) => c.id,
            Self::Builtin(b) => b.choice_id(),
            Self::BReverse => "universal_b_reverse",
            Self::Custom => "menu_custom",
        }
    }
    pub fn name(&self) -> &'a str {
        if self.builtin() == Some(Builtin::Normal) {
            return Builtin::Normal.label();
        }
        match self {
            Self::Draft(d) => &d.name,
            Self::Saved(c) => c.name,
            Self::Builtin(b) => b.label(),
            Self::BReverse => "B-reverse",
            Self::Custom => "Custom (6 slots)",
        }
    }
    pub fn allow_new(&self) -> bool {
        match self {
            Self::Draft(d) => d.new,
            Self::Saved(_) => false,
            Self::Builtin(_) | Self::BReverse | Self::Custom => true,
        }
    }
    pub fn builtin(&self) -> Option<Builtin> {
        match self {
            Self::Draft(d) => d.sequence.builtin,
            Self::Saved(c) => c.sequence.builtin,
            Self::Builtin(b) => Some(*b),
            Self::BReverse | Self::Custom => None,
        }
    }
    /// Compact pages omit unedited templates except the button custom slot.
    fn template(&self, slot: PresetSlot) -> bool {
        matches!(self, Self::BReverse) || !slot.is_button() && matches!(self, Self::Custom)
    }

    fn draft(&self) -> catalog::Draft {
        catalog::Draft {
            id: self.id().into(),
            name: self.name().into(),
            sequence: self.sequence(),
            new: self.allow_new(),
            ..Default::default()
        }
    }
    pub fn sequence(&self) -> Sequence {
        match self {
            Self::Draft(d) => d.sequence,
            Self::Saved(c) => *c.sequence,
            Self::Builtin(b) => Sequence { builtin: Some(*b), ..Sequence::default() },
            Self::BReverse => b_reverse_sequence(),
            Self::Custom => editor::RecipeEditor::custom(),
        }
    }
}
/// A choice without any executable step: nothing to run, test or save as a recipe.
pub(super) fn is_blank(sequence: &Sequence) -> bool {
    sequence.actions().iter().all(|a| *a == Action::Empty)
}
fn b_reverse_sequence() -> Sequence {
    use crate::sequence_config::{Action, Direction};
    let mut sequence = Sequence::default();
    sequence.actions[..3].copy_from_slice(&[
        Action::Drift { direction: Direction::Facing, strength: 1.0, frames: 2 },
        Action::OpponentInput {
            buttons: crate::shared::native_input::MAPPER_B,
            stick: [-0.3, 0.0],
            frames: 2,
        },
        Action::Drift { direction: Direction::Backward, strength: 1.0, frames: 4 },
    ]);
    sequence.len = 3;
    sequence
}

impl MenuSelection {
    /// Build a fresh session from the owned saved catalog. Only differences
    /// from startup need owned records; unchanged file choices remain borrowed.
    /// Never calls the startup static-reference publisher (which would leak).
    pub fn load_saved_recipes(
        &mut self,
        presets: &MenuPresets,
        saved: &crate::sequence_config::Catalog,
        kind: i32,
    ) {
        self.editor = None;
        self.catalog = None;
        let mut records = catalog::Catalog::default();
        for slot in PresetSlot::ALL {
            let options = presets.list(slot).options;
            let entries = saved.entries().iter()
                .filter(|e| e.fighter_kind == kind && e.slot == slot && e.sequence.mode.is_none());
            for (index, old) in options.iter().enumerate() {
                if !entries.clone().any(|e| e.choice == old.id) {
                    records.drafts.insert(
                        (slot as usize, index),
                        catalog::Draft {
                            id: old.id.into(),
                            name: old.name.into(),
                            deleted: true,
                            ..Default::default()
                        },
                    );
                }
            }
            let mut next = options.len() + slot.templates();
            let mut first = None;
            let mut selected = None;
            for entry in entries {
                let old_index = options.iter().position(|o| o.id == entry.choice);
                // A saved template already has a menu slot. Appending it again
                // would let two independent editors write the same TOML entry.
                let index = if let Some(index) = old_index {
                    index
                } else if slot != PresetSlot::AutoReact && entry.choice == Source::Custom.id() {
                    options.len() + slot.custom_offset()
                } else if slot.is_button() && entry.choice == Source::BReverse.id() {
                    options.len() + PresetSlot::B_REVERSE_OFFSET
                } else {
                    let index = next;
                    next += 1;
                    index
                };
                let name = entry.name.clone().unwrap_or_else(|| entry.choice.replace('_', " "));
                if !old_index.is_some_and(|i| {
                    options[i].name == name && *options[i].sequence == entry.sequence
                }) {
                    records.drafts.insert(
                        (slot as usize, index),
                        catalog::Draft {
                            id: entry.choice.clone(),
                            name,
                            sequence: entry.sequence,
                            ..Default::default()
                        },
                    );
                }
                if slot != PresetSlot::AutoReact {
                    first.get_or_insert(index);
                    if entry.default {
                        selected = Some(index);
                    }
                }
            }
            self.choices[slot as usize] = slot.selected_index(options.len(), selected, first);
        }
        if !records.drafts.is_empty() {
            self.catalog = Some(Box::new(records));
        }
        self.apply_fighter_bindings(presets, kind);
        self.bump_recipes();
        self.view_changed();
    }

    pub(super) fn supported_binding(&self, slot: PresetSlot, helper: Builtin) -> bool {
        use crate::fighters::capabilities::{supports, Capability};
        helper != Builtin::Counter || slot.button() == MAPPER_Y
            && supports(self.y_fighter_kind, Capability::DownSpecialCounter)
    }

    /// Keep saved recipes and their indices intact. An unsupported helper
    /// must leave the original physical button available, including R3.
    pub fn apply_fighter_bindings(&mut self, presets: &MenuPresets, kind: i32) {
        self.y_fighter_kind = kind;
        for slot in PresetSlot::BUTTONS {
            let index = self.choices[slot as usize];
            if self.choice_builtin(presets, slot, index).is_some_and(|b| !self.supported_binding(slot, b)) {
                self.choices[slot as usize] = presets.list(slot).options.len()
                    + Builtin::Normal.visible_template_offset().unwrap();
            }
        }
        self.binding_roles_stamp = None;
    }

    /// Only unambiguous responses may run. A conflicting draft suspends its event alone.
    pub fn resolve_reactions(
        &self,
        presets: &MenuPresets,
    ) -> Result<crate::assistance::reaction_rules::Resolved, String> {
        use crate::assistance::reaction_rules::{Candidate, Resolved, MAX_RULES};
        let mut selected = [None; MAX_RULES];
        let mut conflicts = [false; MAX_RULES];
        let slot = PresetSlot::AutoReact;
        for index in self.all_choices(presets, slot) {
            // An incomplete draft suspends only its own rule, never falling back to stale input.
            let Some(sequence) = self.runtime_recipe_snapshot(presets, slot, index) else {
                continue;
            };
            if is_blank(&sequence) || crate::assistance::reaction_rules::validate_response(sequence).is_err() {
                continue;
            }
            if let Some(event) = sequence.reaction.trigger.simple() {
                conflicts[event] |= selected[event].replace(index).is_some();
            }
        }
        let mut result = Resolved::default();
        for (entry, conflict) in selected.into_iter().zip(conflicts) {
            let Some(index) = entry.filter(|_| !conflict) else {
                continue;
            };
            if let Some(sequence) = self.runtime_recipe_snapshot(presets, slot, index) {
                result.add(Candidate { slot: slot as usize, index, sequence })?;
            }
        }
        Ok(result)
    }
    pub(super) fn draft(&self, slot: PresetSlot, index: usize) -> Option<&catalog::Draft> {
        self.catalog.as_ref()?.drafts.get(&(slot as usize, index))
    }
    pub(super) fn catalog_mut(&mut self) -> &mut catalog::Catalog {
        self.catalog.get_or_insert_with(Default::default)
    }
    pub(super) fn source<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> Option<Source<'a>> {
        if let Some(d) = self.draft(slot, index) {
            return d.live().then_some(Source::Draft(d));
        }
        let options = presets.list(slot).options;
        if let Some(c) = options.get(index) {
            return c.sequence.mode.is_none().then_some(Source::Saved(c));
        }
        if slot == PresetSlot::AutoReact {
            return None;
        }
        let offset = index - options.len();
        if offset == slot.custom_offset() {
            return Some(Source::Custom);
        }
        if !slot.is_button() {
            return None;
        }
        // Normal comes first, then Custom and B-reverse, then the remaining helpers.
        let position = match offset {
            0 => 0,
            PresetSlot::B_REVERSE_OFFSET => return Some(Source::BReverse),
            _ => offset.checked_sub(PresetSlot::B_REVERSE_OFFSET)?,
        };
        Builtin::MENU.get(position).copied().map(Source::Builtin)
    }
    /// Resolve only identity for the hot input path; do not copy 32 actions.
    pub fn choice_labels<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> Option<(&'a str, &'a str)> {
        self.source(presets, slot, index).map(|source| (source.id(), source.name()))
    }

    /// Resolves saved or template helper identity without copying its input sequence.
    pub fn choice_builtin(&self, presets: &MenuPresets, slot: PresetSlot, index: usize) -> Option<Builtin> {
        self.source(presets, slot, index).and_then(|source| source.builtin())
    }

    pub fn choice<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> Option<Choice<'a>> {
        self.source(presets, slot, index).map(|source| Choice {
            id: source.id(),
            name: source.name(),
            sequence: source.sequence(),
            allow_new: source.allow_new(),
        })
    }
    pub fn has_pending_rename(&self) -> bool {
        self.catalog.as_ref().is_some_and(|c| !c.pending_names.is_empty()
            || matches!(c.mode, catalog::Mode::Name { .. }))
    }

    // Only explicit Back discards a name. Navigation parks it with its original recipe.
    pub(super) fn park_rename(&mut self) {
        let Some(slot) = self.row.slot() else { return };
        let Some(c) = self.catalog.as_mut() else { return };
        if matches!(c.mode, catalog::Mode::Name { .. }) {
            let key = (slot as usize, self.choices[slot as usize]);
            c.pending_names.insert(key, std::mem::take(&mut c.mode));
        }
    }

    /// Unmarked rename buffer, UTF-8 byte cursor and active controller picker label.
    pub fn rename_presentation(&self) -> Option<(&str, usize, &'static str)> {
        let catalog::Mode::Name { text, cursor, picker } = &self.catalog.as_ref()?.mode else {
            return None;
        };
        Some((
            std::str::from_utf8(text).ok()?,
            *cursor,
            match picker {
                catalog::NamePicker::Alphabet => "Alphabet",
                catalog::NamePicker::Terms => "Predefined terms",
            },
        ))
    }

    /// Current source display name only while the catalog delete confirmation is active.
    pub fn delete_presentation<'a>(&'a self, presets: &'a MenuPresets) -> Option<&'a str> {
        if !matches!(&self.catalog.as_ref()?.mode, catalog::Mode::Delete) {
            return None;
        }
        let slot = self.row.slot()?;
        self.choice_labels(presets, slot, self.choices[slot as usize]).map(|(_, name)| name)
    }

    pub fn managing(&self) -> bool {
        self.catalog.as_ref().is_some_and(|c| c.active())
    }
    /// One past the highest choice index of a slot, templates and added drafts included.
    pub(super) fn choice_end(&self, presets: &MenuPresets, slot: PresetSlot) -> usize {
        let base = presets.list(slot).options.len() + slot.templates();
        let slot_key = slot as usize;
        self.catalog
            .as_ref()
            .and_then(|c| c.drafts.range((slot_key, 0)..(slot_key + 1, 0)).next_back())
            .map_or(base, |((_, index), _)| base.max(index + 1))
    }
    pub(super) fn all_choices<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
    ) -> impl Iterator<Item = usize> + 'a {
        (0..self.choice_end(presets, slot)).filter(move |i| self.source(presets, slot, *i).is_some())
    }
    pub fn recipe_snapshot(&self, presets: &MenuPresets, slot: PresetSlot, index: usize) -> Option<Sequence> {
        let key = (slot as usize, index);
        if let Some(editor) = self.editor.as_ref().filter(|e| e.has(key)) {
            return editor.compiled(key); // Never replace an invalid draft with old saved data.
        }
        self.source(presets, slot, index).map(|s| s.sequence())
    }

    pub(super) fn runtime_source<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> Option<Source<'a>> {
        let source = self.source(presets, slot, index)?;
        if self.menu_preview_disabled && matches!(source, Source::Draft(draft) if draft.new) {
            return None;
        }
        Some(source)
    }

    pub(super) fn runtime_recipe_snapshot(
        &self,
        presets: &MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> Option<Sequence> {
        if self.menu_preview_disabled {
            self.runtime_source(presets, slot, index).map(|source| source.sequence())
        } else {
            self.recipe_snapshot(presets, slot, index)
        }
    }
    pub fn recipe_preview_timing(
        &self,
        presets: &MenuPresets,
        slot: PresetSlot,
        index: usize,
    ) -> Option<Vec<(u32, bool)>> {
        self.recipe_snapshot(presets, slot, index)
            .filter(|sequence| !is_blank(sequence))
            .map(editor::RecipeEditor::preview_timing)
    }

    /// Filter saved choices in place. Only editor drafts need compilation.
    fn visible_sources<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
        quick: bool,
    ) -> impl Iterator<Item = (usize, Source<'a>)> + 'a {
        let visible = move |index| {
            if slot == PresetSlot::AutoReact {
                return None;
            }
            let source = self.source(presets, slot, index)?;
            let key = (slot as usize, index);
            let show = if let Some(editor) = self.editor.as_ref().filter(|editor| editor.has(key)) {
                // An invalid edit hides its saved version as well.
                let sequence = editor.compiled(key)?;
                !sequence.reaction.active() && (!quick || sequence.len > 0 || !source.template(slot))
            } else {
                !quick || !source.template(slot)
            };
            show.then_some(source)
        };
        let selected = self.choices[slot as usize];
        let preferred = visible(selected).and_then(|source| source.builtin());
        let mut seen = [false; Builtin::ALL.len()];
        (0..self.choice_end(presets, slot)).filter_map(move |index| {
            let source = visible(index)?;
            if let Some(helper) = source.builtin() {
                if !self.supported_binding(slot, helper) { return None; }
                // Prefer the selected copy of a helper over the first copy.
                if Some(helper) == preferred && index != selected {
                    return None;
                }
                if std::mem::replace(&mut seen[helper as usize], true) {
                    return None;
                }
            }
            Some((index, source))
        })
    }

    pub(super) fn visible_choices(&self, presets: &MenuPresets, slot: PresetSlot) -> Vec<usize> {
        self.visible_sources(presets, slot, false).map(|(index, _)| index).collect()
    }

    pub(super) fn template_sources(
        &self,
        presets: &MenuPresets,
        destination: (usize, usize),
    ) -> Vec<editor::CopySource> {
        let mut sources = Vec::new();
        for slot in PresetSlot::ALL {
            for index in 0..self.choice_end(presets, slot) {
                if (slot as usize, index) == destination {
                    continue;
                }
                let Some(source) = self.source(presets, slot, index) else {
                    continue;
                };
                if source.id() == Builtin::Normal.choice_id() {
                    continue;
                }
                let Some(sequence) = self.recipe_snapshot(presets, slot, index) else {
                    continue;
                };
                if sequence.mode.is_none() && !is_blank(&sequence) {
                    sources.push(editor::CopySource { slot, index, name: source.name().to_owned() });
                }
            }
        }
        sources
    }
    /// Display names and raw indices in controller cycling order.
    pub fn visible_choice_labels<'a>(
        &'a self,
        presets: &'a MenuPresets,
        slot: PresetSlot,
    ) -> Vec<(usize, &'a str)> {
        self.visible_sources(presets, slot, self.quick_menu)
            .map(|(index, source)| (index, source.name()))
            .collect()
    }

    pub fn choice_position(&self, presets: &MenuPresets, slot: PresetSlot) -> (usize, usize) {
        let current = self.choices[slot as usize];
        let mut position = None;
        let mut count = 0;
        for (index, _) in self.visible_sources(presets, slot, self.quick_menu) {
            if index == current {
                position = Some(count);
            }
            count += 1;
        }
        (position.unwrap_or(count), count)
    }

    pub(super) fn cycle_visible(&self, presets: &MenuPresets, slot: PresetSlot, forward: bool, quick: bool) -> usize {
        let current = self.choices[slot as usize];
        let mut choices = self.visible_sources(presets, slot, quick).map(|(index, _)| index);
        let Some(first) = choices.next() else { return current };
        let mut previous = first;
        let mut second = None;
        for index in choices {
            if forward && previous == current { return index; }
            if !forward && index == current { return previous; }
            second.get_or_insert(index);
            previous = index;
        }
        // Hidden templates cycle from the first full choice or into the first compact one.
        if !forward { previous }
        else if quick || previous == current { first }
        else { second.unwrap_or(first) }
    }

    pub fn name_override(&self, slot: PresetSlot, index: usize) -> Option<&str> {
        self.draft(slot, index).map(|d| d.name.as_str())
    }
    /// Promote the saved snapshot and report whether it still matches the draft.
    pub fn complete_recipe_save(
        &mut self,
        presets: &MenuPresets,
        slot: PresetSlot,
        index: usize,
        sequence: Sequence,
        name: Option<&str>,
    ) -> bool {
        let Some(source) = self.source(presets, slot, index) else {
            return false;
        };
        let sequence_matches = self.recipe_snapshot(presets, slot, index) == Some(sequence);
        let name_matches = match name {
            Some(name) => {
                self.name_override(slot, index).or_else(|| source.builtin().map(|builtin| builtin.label()))
                    == Some(name)
            }
            None => !self.draft(slot, index).is_some_and(|draft| draft.dirty),
        };
        let key = (slot as usize, index);
        let original = source.draft();
        let draft = self.catalog_mut().drafts.entry(key).or_insert(original);
        draft.new = false;
        draft.sequence = sequence;
        if name_matches {
            draft.dirty = false;
        }
        if !draft.dirty {
            if let Some(name) = name {
                draft.name = name.into();
            }
        }
        if let Some(editor) = self.editor.as_mut() {
            editor.record_save(key, sequence);
        }
        // Binding/rule/settings caches must see the committed base even when
        // maintenance consumes completion before input.
        self.bump_recipes();
        sequence_matches && name_matches
    }
    /// Remove an acknowledged recipe and release its active editor and preview.
    pub fn complete_recipe_deletion(&mut self, presets: &MenuPresets, slot: PresetSlot, index: usize) {
        let Some(source) = self.source(presets, slot, index) else {
            return;
        };
        let deleted = catalog::Draft { new: false, deleted: true, ..source.draft() };
        let key = (slot as usize, index);
        self.catalog_mut().pending_names.remove(&key);
        // A Custom saved at its template index becomes reusable after deletion.
        let custom_index = presets.list(slot).options.len() + slot.custom_offset();
        if slot != PresetSlot::AutoReact && index == custom_index {
            self.catalog_mut().drafts.remove(&key);
        } else {
            self.catalog_mut().drafts.insert(key, deleted);
        }
        // Deleted saved recipes must not remain executable through an editor draft.
        if let Some(editor) = self.editor.as_mut() {
            editor.discard(key);
        }
        let was_selected = self.choices[slot as usize] == index;
        if was_selected {
            self.choices[slot as usize] = if slot.is_button() {
                // Cycling to a neighbor would bind an unrelated action immediately.
                slot.default_index(presets.list(slot).options.len())
            } else {
                let visible = self.visible_choices(presets, slot);
                visible
                    .iter()
                    .copied()
                    .find(|i| *i > index)
                    .or_else(|| visible.last().copied())
                    .unwrap_or(custom_index)
            };
        }
        self.bump_recipes();
        if was_selected && self.row.slot() == Some(slot) {
            self.recipe_editing = false;
            self.mode_rule_list = self.mode_editor_origin.is_some();
        }
        self.preview_slot = None;
    }
    /// Drop Training-only tools once per scene transition. Retain unfinished
    /// drafts (including invalid drafts) and any clean editor differing from its
    /// base; a late save acknowledgement will promote that base first.
    pub fn release_training_tools(&mut self, presets: &MenuPresets) {
        let Some(mut editor) = self.editor.take() else {
            return;
        };
        editor.release_tools();
        editor.retain_recipes(|key, sequence, modified| {
            modified
                || sequence.is_none()
                || PresetSlot::ALL
                    .get(key.0)
                    .and_then(|slot| self.source(presets, *slot, key.1))
                    .map(|source| source.sequence())
                    != sequence
        });
        if !editor.is_empty() {
            self.editor = Some(editor);
        }
    }
    pub(super) fn open_rule_rename(&mut self, presets: &MenuPresets) {
        let Some(slot) = self.row.slot() else {
            return;
        };
        let Some(source) = self.source(presets, slot, self.choices[slot as usize]) else {
            return;
        };
        let name = source.name().to_owned();
        self.changed();
        let key = (slot as usize, self.choices[slot as usize]);
        let catalog = self.catalog_mut();
        catalog.assist = true;
        catalog.open_rename(&name);
        if let Some(mode) = catalog.pending_names.remove(&key) { catalog.mode = mode; }
    }

    pub(super) fn open_rule_delete(&mut self) {
        self.changed();
        let catalog = self.catalog_mut();
        catalog.assist = true;
        catalog.mode = catalog::Mode::Delete;
    }

    pub(super) fn manage_input(&mut self, presets: &MenuPresets, buttons: u32, pressed: u32) {
        let Some(slot) = self.row.slot() else {
            return;
        };
        let index = self.choices[slot as usize];
        let rename_seed = self.catalog.as_ref().is_some_and(|c| matches!(c.mode, catalog::Mode::Actions(0)))
            && pressed & MAPPER_A != 0;
        let name = if rename_seed {
            self.source(presets, slot, index).map(|s| s.name().to_owned()).unwrap_or_default()
        } else {
            String::new()
        };
        if pressed & MAPPER_Y != 0
            && self.rename_presentation().is_some_and(|(text, _, _)| text.trim().is_empty())
        {
            self.save_status = Some("Enter a name before applying".into());
            self.content_changed();
            return;
        }
        let assist = self.mode_editor_origin.is_some();
        let c = self.catalog_mut();
        c.assist = assist;
        let event = c.input(buttons, pressed, &name);
        if rename_seed && matches!(c.mode, catalog::Mode::Name { .. }) {
            if let Some(mode) = c.pending_names.remove(&(slot as usize, index)) { c.mode = mode; }
        }
        if matches!(event, catalog::Event::None) {
            return;
        }
        let Some(source) = self.source(presets, slot, index) else {
            return;
        };
        let permanent = source.builtin().is_some() || slot.is_button() && source.id() == Source::BReverse.id();
        let draft = source.draft();
        if permanent && matches!(event, catalog::Event::Rename(_) | catalog::Event::Delete) {
            self.save_status =
                Some("Built-in actions are permanent; select a recipe to rename/delete".into());
            self.catalog_mut().close();
            return;
        }
        match event {
            catalog::Event::None => {}
            catalog::Event::MakeDefault => {
                if !permanent {
                    if let Some(error) = self.recipe_input_error(presets) {
                        self.save_status = Some(format!("Cannot set default: {error}"));
                        return;
                    }
                }
                self.default_requested = true;
                self.save_requested = true;
                self.save_status = Some("Save as startup default requested".into());
                self.changed();
            }
            catalog::Event::Rename(name) => {
                if name == draft.name {
                    self.open_editor(presets, slot);
                    return;
                }
                let renamed = self.catalog_mut().drafts.entry((slot as usize, index)).or_insert(draft);
                renamed.name = name;
                renamed.dirty = true;
                self.bump_recipes();
                self.save_status = Some("Name changed — save sequence".into());
                self.open_editor(presets, slot);
            }
            catalog::Event::Add(copy) => self.add_choice(presets, slot, index, &draft, copy),
            catalog::Event::Delete => {
                if draft.id == Source::Custom.id() && draft.new {
                    self.save_status = Some("Custom is a template; choose a saved option to delete".into());
                } else if draft.new {
                    self.complete_recipe_deletion(presets, slot, index);
                    self.save_status = Some(
                        if assist { "Unsaved rule deleted" } else { "Unsaved sequence discarded" }.into(),
                    );
                } else {
                    self.delete_requested = true;
                    self.save_status = Some("Deleting option...".into());
                }
            }
        }
    }
    /// Why another option cannot be added to this row, if it cannot.
    fn add_refusal(&self, presets: &MenuPresets, slot: PresetSlot) -> Option<String> {
        let user_choices = self
            .visible_sources(presets, slot, false)
            .filter(|(_, source)| source.builtin().is_none())
            .count();
        if user_choices > slot.max_choices() {
            return Some(format!("Maximum {} saved options per row; delete one first", slot.max_choices()));
        }
        (self.choice_end(presets, slot) >= slot.max_choices() * 2)
            .then(|| "Save and restart before adding more options".into())
    }
    /// First unused slot-local id at or after `serial`, including deleted drafts.
    pub(super) fn fresh_choice_id(
        &self,
        presets: &MenuPresets,
        slot: PresetSlot,
        prefix: &str,
        mut serial: usize,
    ) -> (String, usize) {
        let options = presets.list(slot).options;
        let slot_key = slot as usize;
        loop {
            let id = format!("{prefix}_{serial}");
            let taken = options.iter().any(|c| c.id == id)
                || self.catalog.as_ref().is_some_and(|c| {
                    c.drafts.range((slot_key, 0)..(slot_key + 1, 0)).any(|(_, d)| d.id == id)
                });
            if !taken {
                return (id, serial);
            }
            serial += 1;
        }
    }
    /// Adds the choice.
    fn add_choice(
        &mut self,
        presets: &MenuPresets,
        slot: PresetSlot,
        index: usize,
        current: &catalog::Draft,
        copy: bool,
    ) {
        if let Some(refusal) = self.add_refusal(presets, slot) {
            self.save_status = Some(refusal);
            return;
        }
        let next = self.choice_end(presets, slot);
        let (id, serial) = self.fresh_choice_id(presets, slot, "menu_added", next);
        let mut sequence = if copy {
            let Some(sequence) = self.recipe_snapshot(presets, slot, index) else {
                self.save_status =
                    Some("Cannot duplicate: Too many expanded steps; remove a step or delay".into());
                return;
            };
            sequence
        } else {
            editor::RecipeEditor::custom()
        };
        if sequence.builtin.is_some() {
            sequence = editor::RecipeEditor::custom();
        }
        let name = if copy {
            let base = catalog::bounded_name(&current.name, 64 - " copy".len());
            format!("{base} copy")
        } else {
            format!("{} sequence {}", slot.label(), serial + 1)
        };
        self.catalog_mut().drafts.insert(
            (slot as usize, next),
            catalog::Draft { id, name, sequence, new: true, dirty: true, ..Default::default() },
        );
        self.choices[slot as usize] = next;
        self.bump_recipes();
        self.save_status = Some(if copy { "Sequence duplicated" } else { "New sequence" }.into());
        self.open_editor(presets, slot);
        if !copy {
            if let Some(editor) = self.editor.as_mut() {
                editor.jump_step((slot as usize, next), true);
            }
        }
    }
    pub(super) fn open_editor(&mut self, presets: &MenuPresets, slot: PresetSlot) {
        let index = self.choices[slot as usize];
        let Some(source) = self.source(presets, slot, index) else { return };
        let sequence = source.sequence();
        if sequence.mode.is_none() && sequence.builtin.is_none() {
            self.editor
                .get_or_insert_with(|| Box::new(editor::RecipeEditor::default()))
                .ensure((slot as usize, index), sequence);
        }
        self.mode_rule_list = false;
        self.quick_menu = false;
        self.recipe_editing = true;
    }
}
